import java.util.Collections

fun main() {
    val nums = mutableListOf(5, 3, 9)
    val unmod = Collections.unmodifiableList(nums)
    println(runCatching { (unmod as MutableList<Int>).add(0) }.isFailure)
}
