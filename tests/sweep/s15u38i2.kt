// Lambdas whose expected result is a nullable type variable (`generateSequence { 7 }`, `(T) -> R?`), a function value
// wrapped for Java's `computeIfAbsent` (its `Function.apply` returns a type parameter), and a nullable `Int` result.
fun main() {
    println(generateSequence { 7 }.take(3).sum())
    println(generateSequence(1) { if (it < 4) it + 1 else null }.toList())
    val counts = HashMap<String, Int>()
    println(counts.computeIfAbsent("zebra") { it.length })
    val f: (Int) -> Int? = { it * 2 }
    println(f(4))
}
