fun pick(r: Result<Int>): Int = r.fold(onSuccess = { it * 2 }, onFailure = { -1 })

fun pickLong(r: Result<Long>): Long = r.fold(onSuccess = { it * 3L }, onFailure = { -7L })

fun pickBool(r: Result<Boolean>): Boolean = r.fold(onSuccess = { !it }, onFailure = { true })

fun pickSide(r: Result<Int>, extra: Int): Int = r.fold(onSuccess = { it + extra }, onFailure = { extra - 1 })

fun main() {
    println(pick(Result.success(3)))
    println(pick(Result.failure(IllegalStateException("bad"))))
    println(pickLong(Result.success(4L)))
    println(pickLong(Result.failure(IllegalStateException("bad"))))
    println(pickBool(Result.success(true)))
    println(pickBool(Result.failure(IllegalStateException("bad"))))
    println(pickSide(Result.success(10), 5))
    println(pickSide(Result.failure(IllegalStateException("bad")), 5))
}
