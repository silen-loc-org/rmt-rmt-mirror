// A non-null `kotlin.Result` returned by a user generic function or a function type's `invoke`, and a lambda that returns a
// `Result` (row 15u39c5). Library generic reads (`listOf(r)[0]`) are refused, not run.
fun mk(s: String): Result<String> = Result.success(s)
fun mkF(s: String): Result<String> = Result.failure(IllegalStateException(s))
fun <T> ident(x: T): T = x
fun takeRes(a: Result<String>) {
    println("res=$a")
}
fun takeAny(a: Any?) {
    println("any=$a")
}
fun <T> P<T>.orDefault(fallback: T): P<T> = { s -> this(s).recoverCatching { fallback } }
typealias P<T> = (String) -> Result<T>
fun main() {
    val r = mk("x")
    val f = mkF("bad")
    val q = ident(r)
    println(q)
    println(ident(f))
    takeRes(ident(r))
    takeAny(ident(f))
    println(ident(f).exceptionOrNull())
    val p: P<String> = { s -> if (s == "a") mk(s) else mkF(s) }
    val d = p.orDefault("dd")
    println(d("a"))
    println(d("b"))
    println(d("a").getOrNull())
    val lam: () -> Result<String> = { r }
    println(lam())
    println(lam().isSuccess)
    takeAny(lam())
}
