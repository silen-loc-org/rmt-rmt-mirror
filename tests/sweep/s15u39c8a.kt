// A nullable `kotlin.Result` returned by an inline call: `takeIf` of a non-null `Result` and `firstOrNull` of a
// `List<Result<T>>`, as a return and as a print argument (row 15u39c8a; a local of it is row 15u39c8a1).
fun pick(r: Result<Int>): Result<Int>? = r.takeIf { it.isSuccess }
fun pickFail(r: Result<Int>): Result<Int>? = r.takeIf { it.isFailure }

fun <T> firstSuccess(results: List<Result<T>>): Result<T>? = results.firstOrNull { it.isSuccess }

fun main() {
    val ok = Result.success(5)
    val bad: Result<Int> = Result.failure(RuntimeException("x"))
    println(pick(ok))
    println(pick(bad))
    println(pickFail(bad))
    println(ok.takeIf { it.isSuccess })
    println(bad.takeIf { it.isSuccess })
    println(ok.takeIf { it.getOrNull() == 5 })
    println(firstSuccess(listOf(bad, ok)))
    println(firstSuccess(listOf(bad)))
}
