class Outer {
    companion object {
        var label: String = "a"
            set(value) {
                field = value.uppercase()
            }
        var maybe: String? = null
            set(value) {
                field = value
            }
        var list: List<String> = emptyList()
            private set
        var count = 0
            private set
        fun reset(): String {
            label = "b"
            maybe = "m"
            count = count + 1
            count++
            return label + count
        }
    }
}

fun main() {
    Outer.label = "x"
    println(Outer.label)
    Outer.maybe = null
    println(Outer.maybe)
    println(Outer.reset())
}
