// A safe call or a smart cast of a nullable `kotlin.Result` (row 15u39c1a): `?.getOrNull()` on a `Result?` local,
// `getOrNull()` after `!= null`, and `?.getOrNull()` on a `Result?` returned by a call. The inline `getOrNull` reads
// the boxed receiver as its value (`ClassCastException`); kotlinc unboxes it.
fun mk(s: String): Result<String> = Result.success(s)
fun mkF(s: String): Result<String> = Result.failure(IllegalStateException(s))
fun goSafe(r: Result<String>) {
    val n: Result<String>? = r
    println(n?.getOrNull())
}
fun goEnd(r: Result<String>) {
    val n: Result<String>? = r
    if (n != null) println("some ${n.getOrNull()}")
}
fun wrap(r: Result<String>): Result<String>? = r
fun goWrap(r: Result<String>) {
    val w = wrap(r)
    println(w?.getOrNull())
}
fun main() {
    val r = mk("x")
    val f = mkF("bad")
    goSafe(r)
    goSafe(f)
    goEnd(r)
    goEnd(f)
    goWrap(r)
    goWrap(f)
}
