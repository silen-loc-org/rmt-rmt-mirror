class Counter {
    companion object {
        var n = 5
        fun bump(): Int {
            return run { n++ }
        }
    }
}

object Obj {
    var k = 5
    fun bump() {
        apply { k++ }
    }
}

fun main() {
    println(Counter.bump())
    println(Counter.n)
    Obj.bump()
    println(Obj.k)
}
