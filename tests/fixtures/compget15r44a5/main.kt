class Outer {
    companion object {
        private var created = 0
        val createdCount: Int get() = created
        var total = 3
        val doubled: Int
            get() = total * 2
        fun open(): Int {
            created++
            return created
        }
    }
}

fun main() {
    println(Outer.Companion.open())
    println(Outer.Companion.createdCount)
    println(Outer.Companion.doubled)
    Outer.Companion.total = 4
    println(Outer.Companion.doubled)
}
