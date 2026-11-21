sealed interface Result {
    val name: String

    data class Matched(override val name: String) : Result
    data class Missed(val code: Int, override val name: String) : Result
}

fun describe(r: Result): String = when (r) {
    is Result.Matched -> "matched " + r.name
    is Result.Missed -> "missed " + r.code
}

fun main() {
    println(describe(Result.Matched("a")))
    println(describe(Result.Missed(4, "b")))
}
