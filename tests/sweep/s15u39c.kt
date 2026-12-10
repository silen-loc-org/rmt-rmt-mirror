// `kotlin.Result` values in println, string templates, `Any`/`Any?` parameters and `==` (row 15u39c).
fun mk(s: String): Result<String> = Result.success(s)
fun fail(s: String): Result<String> = Result.failure(IllegalStateException(s))
fun show(a: Any?) {
    println("show=$a")
}
fun plain(a: Any) {
    println("plain=$a")
}
fun main() {
    val ok = mk("alpha")
    val bad = fail("beta")
    println(ok)
    println(bad)
    println(mk("gamma"))
    println("ok=$ok")
    println("$bad")
    println("$bad and $ok")
    println(ok.toString())
    show(ok)
    plain(bad)
    show(mk("delta"))
    println(ok == mk("alpha"))
    println(ok == bad)
    println(ok.isSuccess)
    println(ok.getOrNull())
    println(runCatching { "k" }.getOrNull())
    println(runCatching { "m" })
}
