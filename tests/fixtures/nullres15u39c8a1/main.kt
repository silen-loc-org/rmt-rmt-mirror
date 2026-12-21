fun local1(ok: Result<String>) {
    val t = ok.takeIf { it.isSuccess }
    println(t?.getOrNull())
}
fun local2(ok: Result<String>) {
    val t = ok.takeIf { it.isSuccess }
    println(t)
}
fun local3(ok: Result<String>) {
    val t = ok.takeIf { it.isFailure }
    println(t?.isSuccess)
}
fun a(xs: List<Result<String>>) {
    val t = xs.firstOrNull { it.isSuccess }
    println(t?.getOrNull())
    println(t)
}
fun b(xs: List<Result<String>>) {
    val t = xs.firstOrNull { it.isSuccess }
    if (t != null) println(t.getOrNull())
    println(t)
}
fun c(xs: List<Result<String>>) {
    val t = xs.firstOrNull { it.isSuccess }
    println(t!!.isSuccess)
    println(t)
}
fun d(xs: List<Result<String>>) {
    val t = xs.firstOrNull { it.isSuccess }
    println(t?.let { it.getOrNull() })
    println(t)
}
fun main() {
    val ok = Result.success("x")
    val bad = Result.failure<String>(IllegalStateException("bad"))
    local1(ok)
    local1(bad)
    local2(ok)
    local2(bad)
    local3(ok)
    local3(bad)
    a(listOf(bad, ok))
    b(listOf(bad, ok))
    c(listOf(bad, ok))
    d(listOf(bad, ok))
}
