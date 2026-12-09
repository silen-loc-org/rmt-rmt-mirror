// `for (s in x)` over a class with its own `operator fun iterator(): Iterator<String>`: the element is the iterator's
// type argument, so the `next()` result is a `checkcast String` (derived from kotlinc output, sweep `y23`'s `Stepper`).
class Stepper(private val values: List<String>) {
    operator fun iterator(): Iterator<String> = values.asReversed().iterator()
}

fun main() {
    for (s in Stepper(listOf("a", "b", "c"))) print(s)
    println()
}
