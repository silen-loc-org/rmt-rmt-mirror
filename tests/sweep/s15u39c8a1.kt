// A local of a nullable `kotlin.Result` from an inline call (row 15u39c8a1): `takeIf` and `firstOrNull` results, read by
// `?.`, a smart cast, `!!` and as an `Object` (`println(t)`, which passes the box as it is).
fun takeLocal(ok: Result<String>) {
    val t = ok.takeIf { it.isFailure }
    val u = t
    println(u?.exceptionOrNull())
    println(t?.isSuccess)
    println(t)
}
fun first(xs: List<Result<String>>) {
    val t = xs.firstOrNull { it.isSuccess }
    println(t?.getOrNull())
    if (t != null) println(t.getOrNull())
    println(t!!.isSuccess)
    println(t?.let { it.getOrNull() })
    println(t)
}
fun main() {
    val ok = Result.success("x")
    val bad = Result.failure<String>(IllegalStateException("bad"))
    takeLocal(ok)
    takeLocal(bad)
    first(listOf(bad, ok))
}
