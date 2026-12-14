fun pick(r: Result<Int>): Result<Int>? = if (r.isSuccess) r else null

fun main() {
    println(pick(Result.success(5)))
    val q = pick(Result.failure(RuntimeException("x")))
    println(q)
}
