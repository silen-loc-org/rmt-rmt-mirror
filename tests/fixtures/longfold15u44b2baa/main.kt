fun pickLong(r: Result<Long>): Long = r.fold(onSuccess = { it * 3L }, onFailure = { -7L })

fun main() {
    println(pickLong(Result.success(4L)))
    println(pickLong(Result.failure(IllegalStateException("bad"))))
}
