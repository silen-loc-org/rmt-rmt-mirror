fun pick(r: Result<Int>): Int = r.fold(onSuccess = { it * 2 }, onFailure = { -1 })

fun main() {
    println(pick(Result.success(3)))
    println(pick(Result.failure(IllegalStateException("bad"))))
}
