// The `!!` of a nullable `kotlin.Result` call (row 15u39c8a1): the value of `x!!` is the underlying value. Run-correct,
// bytes differ (child row 15u39c8a1a). `println(x!!)`, an `Any` local, a template part, a `Result` parameter and return.
fun takeAny(a: Any) { println(a) }
fun takeRes(r: Result<String>) { println(r.getOrNull()) }
fun c1(xs: List<Result<String>>) {
    val a: Any = xs.firstOrNull { it.isSuccess }!!
    println(a)
}
fun c2(xs: List<Result<String>>) {
    println("${xs.firstOrNull { it.isSuccess }!!}")
}
fun c3(xs: List<Result<String>>) {
    takeRes(xs.firstOrNull { it.isSuccess }!!)
    takeAny(xs.firstOrNull { it.isSuccess }!!)
}
fun c4(xs: List<Result<String>>): Result<String> = xs.firstOrNull { it.isSuccess }!!
fun c5(ok: Result<String>) {
    println(ok.takeIf { it.isSuccess }!!.getOrNull())
    println(ok.takeIf { it.isSuccess }!!.isSuccess)
    println(ok.takeIf { it.isSuccess }!!)
}
fun main() {
    val ok = Result.success("x")
    val bad = Result.failure<String>(IllegalStateException("bad"))
    c1(listOf(bad, ok))
    c2(listOf(bad, ok))
    c3(listOf(bad, ok))
    println(c4(listOf(bad, ok)))
    c5(ok)
}
