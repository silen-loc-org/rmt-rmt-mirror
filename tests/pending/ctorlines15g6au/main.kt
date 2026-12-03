class Failure(val text: String, val code: Int, val note: String?)

class Report(
    val failures: List<Failure>, val cause: Exception? = null,
    val target: Any? = null,
    message: String = "none"
) {
    constructor(
        vararg failures: Failure, cause: Exception? = null, target: Any? = null,
        message: String = "x"
    ) : this(
        failures.asList(),
        cause,
        target,
        message
    )

    fun size(): Int = failures.size
}

fun main() {
    println(Report(Failure("a", 1, null)).size())
}
