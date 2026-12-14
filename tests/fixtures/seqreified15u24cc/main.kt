fun main() {
    val d = ArrayList<Double>()
    listOf<Any>(1, "s", 2.0).filterIsInstanceTo<Double, ArrayList<Double>>(d)
    println(d)
}
