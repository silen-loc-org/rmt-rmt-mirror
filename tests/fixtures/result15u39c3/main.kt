// `kotlin.Result` stored in a local of another type (row 15u39c3): `box-impl` before `astore`.
fun mk(s: String): Result<String> = Result.success(s)
fun mkF(s: String): Result<String> = Result.failure(IllegalStateException(s))
fun takeAny(a: Any?) {
    println("any=$a")
}
fun goAny(r: Result<String>) {
    val a: Any? = r
    println(a)
}
fun goNullable(r: Result<String>) {
    val nn: Result<String>? = r
    println(nn)
}
fun goTemplate(r: Result<String>) {
    val a: Any? = r
    println("a=$a")
}
fun goTake(r: Result<String>) {
    val a: Any = r
    takeAny(a)
}
fun goTwice(r: Result<String>) {
    val a: Any = r
    val b: Any? = a
    println(b)
}
fun main() {
    val r = mk("x")
    val f = mkF("bad")
    goAny(r)
    goAny(f)
    goNullable(r)
    goNullable(f)
    goTemplate(r)
    goTake(f)
    goTwice(r)
}
