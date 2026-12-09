sealed class R { class Ok(val v: Int) : R(); class Err(val m: String) : R() }
fun show(r: R) = when (r) { is R.Ok -> "ok ${r.v}"; is R.Err -> "err ${r.m}" }
fun main() { println(show(R.Ok(1))); println(show(R.Err("x"))) }
