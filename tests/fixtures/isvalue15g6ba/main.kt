sealed interface Result {
    data class Matched(val text: String) : Result
    data class Missed(val code: Int) : Result
}

fun direct(r: Result): Boolean = r is Result.Matched

fun lambda(r: Result): () -> Boolean = { r is Result.Matched }

fun main() {
    println(direct(Result.Matched("a")))
    println(lambda(Result.Missed(1))())
}
