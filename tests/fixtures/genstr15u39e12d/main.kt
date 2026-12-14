sealed interface Step<out T> {
    data class Done<T>(val value: T) : Step<T>
    data class Retry(val reason: String) : Step<Nothing>
}

fun main() {
    val steps = listOf<Step<Int>>(Step.Done(4), Step.Retry("slow"), Step.Done(9))
    println(steps.map { if (it is Step.Done) it.value.toString() else "-" })
}
