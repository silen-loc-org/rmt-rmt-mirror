open class Counter(start: Int) {
    protected open var step: Int = 1
    var value: Int = start

    fun tick(): Int {
        value += step
        return value
    }
}

class DoubleCounter(start: Int) : Counter(start) {
    override var step: Int = 2
        set(v) {
            field = if (v < 1) 1 else v
        }
}

fun main() {
    println(Counter(1).tick())
    println(DoubleCounter(3).tick())
}
