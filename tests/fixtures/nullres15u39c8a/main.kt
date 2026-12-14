fun pick(r: Result<Int>): Result<Int>? = r.takeIf { it.isSuccess }

fun <T> firstSuccess(results: List<Result<T>>): Result<T>? = results.firstOrNull { it.isSuccess }

fun main() {
    val r = Result.success(5)
    println(r.takeIf { it.isSuccess })
    val f: Result<Int> = Result.failure(RuntimeException("x"))
    println(f.takeIf { it.isSuccess })
    println(pick(r))
    println(firstSuccess(listOf(f, r)))
    println(firstSuccess(listOf(f)))
}
