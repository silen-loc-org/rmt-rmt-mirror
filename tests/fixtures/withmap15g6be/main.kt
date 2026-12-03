fun lambdaArg(xs: List<String>): Int = with(xs.map { it.length }) { size + sum() }

fun refArg(xs: List<String>): Int = with(xs.map(String::length)) { size + sum() }

fun main() {
    println(lambdaArg(listOf("a", "bb")))
    println(refArg(listOf("a", "bb")))
}
