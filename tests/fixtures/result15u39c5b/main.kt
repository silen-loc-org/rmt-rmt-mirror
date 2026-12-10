// A `kotlin.Result` stored in a container whose element type is a type parameter (row 15u39c5b): a `vararg` of
// `Result`s is an array of `kotlin/Result` with each element boxed (`box-impl; aastore`), `add` boxes the element, and
// each lambda, loop or `first()` read of it unboxes it (derived from kotlinc output).
fun mk(s: String): Result<String> = Result.success(s)
fun mkF(s: String): Result<String> = Result.failure(IllegalStateException(s))
fun main() {
    val r = mk("x")
    val f = mkF("bad")
    val two = listOf(r, f)
    println(two.count { it.isFailure })
    println(two)
    println(two.map { it.getOrDefault("d") })
    println(two.filter { it.isFailure }.size)
    println(two.any { it.isFailure })
    two.forEach { println(it.isSuccess) }
    println(two.fold(0) { acc, x -> if (x.isFailure) acc + 1 else acc })
    for (x in two) println(x.exceptionOrNull()?.message)
    println(two.first().isSuccess)
    println(two[1].isFailure)
    val ms = mutableListOf<Result<String>>()
    ms.add(r)
    ms.add(f)
    println(ms.count { it.isFailure })
    println(ms)
    val arr = arrayOf(r, f)
    println(arr.count { it.isFailure })
    val pair = Pair(r, 1)
    val pf = pair.first.getOrDefault("d")
    println(pf)
    println(listOf(pair).map { it.first.getOrDefault("d") })
    println(pair)
}
