interface Server {
    fun start(): Server
    fun stop(): Server
}

class Box(val f: (String) -> String) {
    var v: String = ""
}

fun make(f: (String) -> String, name: String, graceful: Boolean) = object : Server {
    private val box = Box(f)

    override fun start(): Server = apply {
        box.v = f(name)
        println(box.v)
    }

    override fun stop(): Server = apply {
        if (graceful) {
            println(name)
        }
        box.v = ""
    }
}

fun main() {
    make({ it + "!" }, "a", true).start().stop()
}
