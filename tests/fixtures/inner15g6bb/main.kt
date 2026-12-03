package probe

import probe.Result.Matched

sealed interface Result {
    data class Matched(val text: String) : Result
    data class Missed(val code: Int) : Result
}

fun isMatched(r: Result): Boolean = r is Matched

fun check(f: (String) -> Result): (String) -> Boolean = { f(it) is Matched }

fun main() {
    println(isMatched(Result.Missed(1)))
    println(check { Result.Missed(1) }("a"))
}
