import java.util.Collections

fun main() {
    val nums = mutableListOf(5, 3, 9, 1, 7)
    val unmod = Collections.unmodifiableList(nums)
    println(runCatching { (unmod as MutableList<Int>).add(0) }.isFailure)
    println(runCatching { nums.add(4) }.isSuccess)
    println(nums)
}
