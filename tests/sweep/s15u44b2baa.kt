fun pickLong(r: Result<Long>): Long = r.fold(onSuccess = { it * 3L }, onFailure = { -7L })

fun pickLongSide(r: Result<Long>, extra: Long): Long = r.fold(onSuccess = { it + extra }, onFailure = { extra - 1L })

fun pickBool(r: Result<Boolean>): Boolean = r.fold(onSuccess = { !it }, onFailure = { true })

fun pickBoolSide(r: Result<Boolean>, flag: Boolean): Boolean = r.fold(onSuccess = { it && flag }, onFailure = { !flag })

fun main() {
    println(pickLong(Result.success(4L)))
    println(pickLong(Result.failure(IllegalStateException("bad"))))
    println(pickLongSide(Result.success(10L), 5L))
    println(pickLongSide(Result.failure(IllegalStateException("bad")), 5L))
    println(pickBool(Result.success(true)))
    println(pickBool(Result.failure(IllegalStateException("bad"))))
    println(pickBoolSide(Result.success(true), false))
    println(pickBoolSide(Result.failure(IllegalStateException("bad")), true))
}
