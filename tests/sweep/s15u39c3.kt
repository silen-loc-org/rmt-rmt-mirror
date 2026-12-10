// A non-null `kotlin.Result` stored in a local of another type, and an `if` or `when` value of `Any` with a `Result`
// branch (row 15u39c3).
fun mk(s: String): Result<String> = Result.success(s)
fun mkF(s: String): Result<String> = Result.failure(IllegalStateException(s))
fun takeAny(a: Any?) {
    println("any=$a")
}
fun goAny(r: Result<String>) {
    val a: Any? = r
    println(a)
}
fun goNonNull(r: Result<String>) {
    val a: Any = r
    val b: Any? = a
    println("b=$b")
}
fun goNullable(r: Result<String>) {
    val nn: Result<String>? = r
    println(nn)
}
fun goVar(r: Result<String>) {
    var v: Any = r
    println(v)
    v = 2
    println(v)
}
fun goIf(r: Result<String>, c: Boolean) {
    val a: Any = if (c) r else 1
    println(a)
}
fun goWhen(r: Result<String>, k: Int) {
    val a: Any = when (k) {
        0 -> r
        else -> "k"
    }
    takeAny(a)
}
fun main() {
    val r = mk("x")
    val f = mkF("bad")
    goAny(r)
    goAny(f)
    goNonNull(f)
    goNullable(r)
    goNullable(f)
    goVar(r)
    goIf(r, true)
    goIf(f, true)
    goIf(r, false)
    goWhen(r, 0)
    goWhen(f, 1)
}
