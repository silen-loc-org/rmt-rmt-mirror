fun main() { val xs = intArrayOf(5, 2, 8, 1); xs.sort(); println(xs.contentToString()); println(xs.binarySearch(5)); val ys = xs.map { it * 2 }.toIntArray(); println(ys.sum()) }
