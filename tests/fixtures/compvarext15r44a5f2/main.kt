class Holder {
    companion object {
        var String.label: String
            get() = this + "!"
            set(value) { println(value) }

        fun run(): String {
            val s = "a"
            s.label = "x"
            return s.label
        }
    }

    fun go(): String = "q".label
}

fun main() {
    println(Holder.run())
    println(Holder().go())
}
