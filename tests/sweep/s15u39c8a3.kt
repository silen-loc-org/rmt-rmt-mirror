// A safe read of a nullable `kotlin.Result` returned by a non-inline generic call (row 15u39c8a3):
// `fs(listOf(ok))?.getOrNull()`, `fs` a `firstOrNull` over `List<Result<T>>` returning `Result<T>?`.
// The generic return is the element's box (`checkcast kotlin/Result`, not boxed again), and the inline
// `getOrNull` takes the unboxed value. Was `ClassCastException` (`kotlin.Result` to `Integer`).
fun <T> fs(xs: List<Result<T>>): Result<T>? = xs.firstOrNull()
fun ints(ok: Result<Int>) {
    println(fs(listOf(ok))?.getOrNull())
}
fun strs(ok: Result<String>, bad: Result<String>) {
    println(fs(listOf(ok))?.getOrNull())
    println(fs(listOf(bad))?.getOrNull())
    println(fs(listOf(bad))?.isSuccess)
    println(fs(listOf(bad))?.exceptionOrNull())
    println(fs(emptyList<Result<String>>())?.getOrNull())
}
fun main() {
    ints(Result.success(3))
    ints(Result.failure(IllegalStateException("bad")))
    strs(Result.success("x"), Result.failure(IllegalStateException("bad")))
}
