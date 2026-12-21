class Host(val n: Int) {
    fun make(): Any {
        class Local {
            val f: () -> Int = { n * 4 }
            override fun toString() = f().toString()
        }
        return Local()
    }

    fun direct(): Any {
        class Local {
            val h: Int = n + 1
            override fun toString() = h.toString()
        }
        return Local()
    }
}

fun main() {
    println(Host(7).make())
    println(Host(20).direct())
}
