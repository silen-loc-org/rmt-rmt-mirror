fun readInt(r: Result<Int>): Int = r.getOrThrow()

fun readText(r: Result<String>): String = r.getOrThrow()

fun withDefault(r: Result<Int>): Int = r.getOrDefault(7)

fun main() {
    val ok = Result.success(4)
    println(ok.getOrThrow())
    val x = ok.getOrThrow()
    println(x + 1)
    println(readInt(Result.success(3)))
    println(readText(Result.success("text")))
    println(withDefault(Result.failure(RuntimeException("boom"))))
    println(withDefault(Result.success(9)))
}
