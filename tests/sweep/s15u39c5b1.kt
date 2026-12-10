// `kotlin.Result` stored in a container of a type parameter (row 15u39c5b): a `vararg` list read by `first()`, `[1]`, `fold`,
// `forEach`, `any`, `filter`, `for`, an `Array` count, and a `MutableList` of `add`s printed as a whole.
fun mk(s: String): Result<String> = Result.success(s)
fun mkF(s: String): Result<String> = Result.failure(IllegalStateException(s))
fun main() {
    val r = mk("x")
    val f = mkF("bad")
    val xs = listOf(r, f)
    println(xs.first().isSuccess)
    println(xs[1].exceptionOrNull()?.message)
    println(xs.fold(0) { acc, x -> if (x.isFailure) acc + 10 else acc + 1 })
    xs.forEach { println(it.isFailure) }
    println(xs.any { it.isFailure })
    println(xs.filter { it.isSuccess }.size)
    for (x in xs) println(x.getOrNull())
    val ms = mutableListOf<Result<String>>()
    ms.add(f)
    ms.add(r)
    println(ms)
    println(ms.count { it.isFailure })
}
