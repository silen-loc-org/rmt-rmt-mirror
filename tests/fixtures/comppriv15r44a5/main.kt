class Outer {
    companion object {
        var n = 1
        private var secret = 2
        var label: String = "a"
        fun read(): Int = secret
        fun bump(): Int {
            secret++
            return secret
        }
        fun set(): Int {
            secret = 5
            secret += 3
            n = 4
            return secret + n
        }
    }

    fun inside(): Int {
        n = 7
        n++
        secret = 9
        secret += 2
        label = "z"
        return n + secret
    }
}

fun main() {
    println(Outer().inside())
    Outer.label = "q"
    println(Outer.label)
    println(Outer.read())
    println(Outer.n++)
    println(++Outer.n)
    println(Outer.bump())
    println(Outer.set())
}
