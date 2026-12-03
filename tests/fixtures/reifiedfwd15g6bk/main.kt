class Box<T>(val type: Class<T>, val f: (String) -> T) {
    companion object {
        inline operator fun <reified T> invoke(noinline f: (String) -> T) = Box(T::class.java, f)
    }
}

enum class Colour { RED, GREEN }

inline fun <reified T : Enum<T>> enumBox() = Box<T>(::enumValueOf)

fun colours() = enumBox<Colour>()

fun main() {
    println(colours().f("RED"))
}
