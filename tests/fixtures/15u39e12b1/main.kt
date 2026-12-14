fun g(r: Result<Int>): Int = r.getOrThrow()

fun h(r: Result<String>): String = r.getOrThrow()

fun a(r: Result<Int>): Int = r.getOrDefault(7)

fun main() {
    println(g(Result.success(3)))
    println(h(Result.success("a")))
    println(a(Result.failure(RuntimeException())))
    val r = Result.success(4)
    println(r.getOrThrow())
}
