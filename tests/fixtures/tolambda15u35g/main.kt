fun main() {
    val ops: Map<String, (Double, Double) -> Double> = mapOf(
        "add" to { a, b -> a + b },
        "pow" to { a, b -> Math.pow(a, b) },
    )
    for ((name, op) in ops) println("$name ${op(2.0, 5.0)}")
}
