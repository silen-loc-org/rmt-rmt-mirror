class Host(val n: Int) {
    fun make(): Any = object {
        val f: () -> Int = { n * 2 }
        override fun toString() = f().toString()
    }
}

class Initer(val n: Int) {
    fun make(): Any = object {
        val g: Int = 0
        init {
            val h = { n + 1 }
            println(h())
        }
        override fun toString() = g.toString()
    }
}

class Member(val n: Int) {
    fun make(): Any = object {
        fun calc(): Int {
            val k = { n * 3 }
            return k()
        }
        override fun toString() = calc().toString()
    }
}

class Both(val n: Int) {
    fun make(): Any = object {
        val f: () -> Int = { n * 2 }
        override fun toString() = f().toString() + g()
        fun g(): String = n.toString()
    }
}

class Direct(val n: Int) {
    fun make(): Any = object {
        val h: Int = n + 1
        val f: () -> Int = { h * 10 }
        override fun toString() = f().toString()
    }
}

fun main() {
    println(Host(21).make())
    println(Initer(20).make())
    println(Member(5).make())
    println(Both(21).make())
    println(Direct(4).make())
}
