// A nullable `kotlin.Result` given a non-null `Result` (row 15u39c1): a `Result?` parameter, a `Result?` local
// (`== null`, row 15u39c1b), a template part, and a `Result?` return.
fun mk(s: String): Result<String> = Result.success(s)
fun mkF(s: String): Result<String> = Result.failure(IllegalStateException(s))
fun takeNullable(r: Result<String>?) {
    println(r)
}
fun goIsNull(r: Result<String>) {
    val n: Result<String>? = r
    println(n == null)
}
fun goPass(r: Result<String>) {
    val n: Result<String>? = r
    takeNullable(n)
    println("n=$n")
}
fun wrap(r: Result<String>): Result<String>? = r
fun goWrap(r: Result<String>) {
    println("w=${wrap(r)}")
    takeNullable(wrap(r))
}
fun main() {
    val r = mk("x")
    val f = mkF("bad")
    goIsNull(r)
    goIsNull(f)
    goPass(r)
    goPass(f)
    takeNullable(r)
    takeNullable(null)
    goWrap(r)
    goWrap(f)
}
