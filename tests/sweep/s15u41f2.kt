// `listOf` of lambdas: the element type is the lambda's function type (`List<() -> Int>`), in a property
// (field and getter Signatures, metadata), a local, a call of an element, a typed lambda, and `mapOf` of `to`.
val fs = listOf({ 1 }, { 2 })
val typed = listOf({ x: Int -> x + 1 })
val pairs = mapOf("a" to { 3 })

class Bank {
    val steps = listOf({ 10 }, { 20 })
    fun total(): Int {
        var sum = 0
        for (step in steps) sum += step()
        return sum
    }
}

fun main() {
    println(fs[0]() + fs[1]())
    println(fs.size)
    println(typed[0](4))
    println(pairs["a"]!!())
    println(Bank().total())
    val local = listOf({ "x" }, { "y" })
    println(local[1]())
}
