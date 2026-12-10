// `kotlin.Result` returned from a function that does not return `Result` (row 15u39c2): `box-impl` before `areturn`.
fun mk(s: String): Result<String> = Result.success(s)
fun mkF(s: String): Result<String> = Result.failure(IllegalStateException(s))
fun takeAny(a: Any?) {
    println("any=$a")
}
fun retAny(r: Result<String>): Any = r
fun retAnyN(r: Result<String>): Any? = r
fun retBlock(r: Result<String>): Any {
    return r
}
fun retLocal(r: Result<String>): Any {
    val a = r
    return a
}
fun main() {
    val r = mk("x")
    val f = mkF("bad")
    println(retAny(r))
    println(retAny(f))
    println(retAnyN(r))
    println(retBlock(f))
    println(retLocal(r))
    println("v=${retAny(r)}")
    takeAny(retAny(mk("z")))
}
