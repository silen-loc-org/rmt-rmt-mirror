// A nullable `kotlin.Result` given a non-null `Result` (row 15u39c1): a `Result?` parameter, a template part, a
// `Result?` local passed on, and a return of `Result?`. kotlinc boxes the value by `box-impl`; the nullable value is
// the box.
fun mk(s: String): Result<String> = Result.success(s)
fun mkF(s: String): Result<String> = Result.failure(IllegalStateException(s))
fun takeNullable(r: Result<String>?) {
    println(r)
}
fun goParam(r: Result<String>) {
    takeNullable(r)
}
fun goNull() {
    takeNullable(null)
}
fun goTemplate(r: Result<String>) {
    val n: Result<String>? = r
    println("n=$n")
}
fun goTemplateOnly(r: Result<String>) {
    val n: Result<String>? = r
    println("$n")
}
fun goPass(r: Result<String>) {
    val n: Result<String>? = r
    takeNullable(n)
}
fun wrap(r: Result<String>): Result<String>? = r
fun goReturn(r: Result<String>) {
    println(wrap(r))
}
fun main() {
    val r = mk("x")
    val f = mkF("bad")
    goParam(r)
    goParam(f)
    goNull()
    goTemplate(r)
    goTemplate(f)
    goTemplateOnly(r)
    goTemplateOnly(f)
    goPass(r)
    goPass(f)
    goReturn(r)
    goReturn(f)
}
