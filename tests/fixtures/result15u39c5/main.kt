// `kotlin.Result` returned by a non-inline generic function (row 15u39c5): `checkcast kotlin/Result; unbox-impl()`
// where the value is needed, the boxed `Result` as is where an `Any` is.
fun mk(s: String): Result<String> = Result.success(s)
fun mkF(s: String): Result<String> = Result.failure(IllegalStateException(s))
fun <T> ident(x: T): T = x
fun takeRes(a: Result<String>) {
    println("res=$a")
}
fun takeAny(a: Any?) {
    println("any=$a")
}
fun main() {
    val r = mk("x")
    val f = mkF("bad")
    println(ident(f).isFailure)
    println(ident(r).getOrNull())
    println(ident(f).exceptionOrNull())
    println("q=${ident(r)}")
    println(ident(r).map { it + "!" }.getOrNull())
    println(ident(r) == mk("x"))
    println(ident(r).isSuccess)
    val q = ident(r)
    println(q.getOrNull())
    takeRes(ident(r))
}
