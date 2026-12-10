// A `kotlin.Result` added to a `MutableList<Result>` and counted through an inline lambda (row 15u39c5b): `add` stores the
// unboxed value; rmt counts 0 where kotlinc counts 1.
fun mk(s: String): Result<String> = Result.success(s)
fun mkF(s: String): Result<String> = Result.failure(IllegalStateException(s))
fun main() {
    val ms = mutableListOf<Result<String>>()
    ms.add(mk("x"))
    ms.add(mkF("bad"))
    println(ms.count { it.isFailure })
}
