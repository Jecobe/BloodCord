//! Email and password login for a user account. Both are typed here, sent only
//! to Discord and never stored; only the token Discord answers with is saved.
use crate::store;
use serde_json::{json, Value};
use std::io::{BufRead, Write};

const API: &str = "https://discord.com/api/v10/auth";

#[derive(Debug, PartialEq)]
enum Answer {
    Token(String),
    TwoFactor { ticket: String, instance: Value },
    Refused(String),
}

fn read(status: u16, body: &Value) -> Answer {
    if let Some(token) = body["token"].as_str() {
        return Answer::Token(token.into());
    }
    if body["mfa"] == true {
        return match body["ticket"].as_str() {
            Some(t) if body["totp"] != false => Answer::TwoFactor { ticket: t.into(), instance: body["login_instance_id"].clone() },
            _ => Answer::Refused("this account needs a kind of two-factor login BloodCord does not have".into()),
        };
    }
    if !body["captcha_key"].is_null() {
        return Answer::Refused("Discord wants a captcha, which BloodCord cannot show. Run bloodcord-guard --browser instead".into());
    }
    // Field errors are nested: errors.<field>._errors[0].message
    let field = body["errors"].as_object().and_then(|e| e.values().find_map(|f| f["_errors"][0]["message"].as_str()));
    let why = field.or_else(|| body["message"].as_str()).unwrap_or("no reason given");
    Answer::Refused(format!("Discord said: {why} ({status})"))
}

// Reads one line with the terminal not showing it.
#[cfg(unix)]
fn hidden(prompt: &str) -> std::io::Result<String> {
    let mut old: libc::termios = unsafe { std::mem::zeroed() };
    if unsafe { libc::tcgetattr(0, &mut old) } != 0 {
        return Err(std::io::Error::other("run this in your own terminal"));
    }
    let mut quiet = old;
    quiet.c_lflag &= !libc::ECHO;
    unsafe { libc::tcsetattr(0, libc::TCSANOW, &quiet) };
    let line = ask(prompt);
    unsafe { libc::tcsetattr(0, libc::TCSANOW, &old) };
    println!();
    line
}

#[cfg(windows)]
fn hidden(prompt: &str) -> std::io::Result<String> {
    use windows_sys::Win32::System::Console::{GetConsoleMode, GetStdHandle, SetConsoleMode, ENABLE_ECHO_INPUT, STD_INPUT_HANDLE};
    let input = unsafe { GetStdHandle(STD_INPUT_HANDLE) };
    let mut old = 0;
    if unsafe { GetConsoleMode(input, &mut old) } == 0 {
        return Err(std::io::Error::other("run this in your own terminal"));
    }
    unsafe { SetConsoleMode(input, old & !ENABLE_ECHO_INPUT) };
    let line = ask(prompt);
    unsafe { SetConsoleMode(input, old) };
    println!();
    line
}

fn ask(prompt: &str) -> std::io::Result<String> {
    print!("{prompt}");
    std::io::stdout().flush()?;
    let mut line = String::new();
    std::io::stdin().lock().read_line(&mut line)?;
    Ok(line.trim_end_matches(['\r', '\n']).to_string())
}

pub async fn run() -> Result<(), String> {
    let text = |e: std::io::Error| e.to_string();
    let web = reqwest::Client::builder()
        .user_agent("BloodCord/0.1")
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .timeout(std::time::Duration::from_secs(20))
        .build()
        .map_err(|e| e.to_string())?;
    let post = |path: &'static str, body: Value| {
        let request = web.post(format!("{API}/{path}")).json(&body);
        async move {
            let r = request.send().await.map_err(|e| e.to_string())?;
            let status = r.status().as_u16();
            Ok::<Answer, String>(read(status, &r.json().await.unwrap_or(Value::Null)))
        }
    };

    println!("Discord forbids unofficial clients and can ban this account. Use a spare.");
    let email = ask("Email: ").map_err(text)?;
    let password = hidden("Password (hidden): ").map_err(text)?;
    let mut answer = post("login", json!({"login": email.trim(), "password": password, "undelete": false})).await?;
    if let Answer::TwoFactor { ticket, instance } = answer {
        let code = ask("Code from your authenticator app: ").map_err(text)?;
        answer = post("mfa/totp", json!({"code": code.trim(), "ticket": ticket, "login_instance_id": instance})).await?;
    }
    match answer {
        Answer::Token(token) => {
            let path = store::save("user-token", &token).map_err(text)?;
            println!("Logged in. Token saved to {}. Start BloodCord with: bloodcord-guard --user", path.display());
            Ok(())
        }
        Answer::TwoFactor { .. } => Err("Discord asked for the code again".into()),
        Answer::Refused(why) => Err(why),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_kind_of_answer() {
        assert_eq!(read(200, &json!({"token": "t"})), Answer::Token("t".into()));
        assert!(matches!(read(200, &json!({"mfa": true, "ticket": "k", "totp": true})), Answer::TwoFactor { .. }));
        assert!(matches!(read(400, &json!({"captcha_key": ["captcha-required"]})), Answer::Refused(w) if w.contains("captcha")));
        let wrong = json!({"message": "Invalid Form Body", "errors": {"login": {"_errors": [{"message": "Login or password is invalid."}]}}});
        assert!(matches!(read(400, &wrong), Answer::Refused(w) if w.contains("password is invalid")));
    }
}
