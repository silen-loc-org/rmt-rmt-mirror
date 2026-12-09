var x = 0
    set(v) {
        field = v * 2
    }

class Box {
    var y = 0
        set(v) {
            field = v + 1
        }

    var z = 0
        set(v) {
            require(v >= 0)
            field = v
        }

    var w = 0
        set(v) {
            println(field)
            field = v
        }

    var q = 0
        private set(v) {
            field = v - 1
        }

    fun bump() {
        q = 3
    }
}

fun main() {
    x = 5
    println(x)
    val b = Box()
    b.y = 4
    b.z = 2
    b.w = 7
    b.bump()
    println(b.y)
    println(b.z)
    println(b.w)
}
