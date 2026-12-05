class Box(val items: List<String>)

class V(private val act: (List<String>) -> Int) {
    fun go(boxes: List<Box>): Int =
        boxes.run {
            when (size) {
                0 -> 0
                else -> act(flatMap { it.items })
            }
        }
}

fun main() {
    println(V { it.size }.go(listOf(Box(listOf("a")), Box(listOf("b", "c")))))
}
