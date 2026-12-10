fun mk(s: String): Result<String> = Result.success(s)
fun mkF(s: String): Result<String> = Result.failure(IllegalStateException(s))
fun takeAny(a: Any?) {
    println("any=$a")
}
fun takeAnyN(a: Any) {
    println("anyN=$a")
}
fun main() {
    val r = mk("x")
    val f = mkF("bad")
    println(r)
    println(f)
    println(mk("q"))
    println("t=$r")
    println("$r")
    println("$f $r")
    println(r.toString())
    takeAny(r)
    takeAnyN(f)
    takeAny(mk("z"))
    println(r == mk("x"))
}
