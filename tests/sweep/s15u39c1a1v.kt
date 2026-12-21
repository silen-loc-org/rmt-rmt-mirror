// The unboxed `it` of an inline lambda on a nullable `kotlin.Result` (row 15u39c1a1), beside the shapes it must not
// change: `run { getOrNull() }` on a nullable parameter (receiver `this` of the lambda), `takeIf` (the box is returned,
// so it is kept), and a user value class `V?` read through `?.let { it.x }` and `?.run { x }`.
@JvmInline
value class V(val x: Int)
fun runNull(r: Result<String>?) {
    println(r?.run { getOrNull() })
}
fun takeIfOk(r: Result<String>?) {
    println(r?.takeIf { it.isSuccess })
}
fun vLet(v: V?) {
    println(v?.let { it.x })
}
fun vRun(v: V?) {
    println(v?.run { x })
}
fun main() {
    val ok = Result.success("x")
    val bad = Result.failure<String>(IllegalStateException("bad"))
    runNull(ok)
    runNull(bad)
    runNull(null)
    takeIfOk(ok)
    takeIfOk(bad)
    vLet(V(4))
    vLet(null)
    vRun(V(5))
    vRun(null)
}
