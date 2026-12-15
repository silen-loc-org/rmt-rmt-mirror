fun pickBool(r: Result<Boolean>): Boolean = r.fold(onSuccess = { !it }, onFailure = { true })

fun main() {
    println(pickBool(Result.success(true)))
    println(pickBool(Result.failure(IllegalStateException("bad"))))
}
