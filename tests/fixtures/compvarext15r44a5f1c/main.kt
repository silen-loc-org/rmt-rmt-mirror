class Box {
    companion object {
        var counter: Int
            get() = 1
            set(value) { println(value) }

        fun run(): Int {
            counter = 4
            return counter
        }
    }
}

fun main() {
    println(Box.run())
}
