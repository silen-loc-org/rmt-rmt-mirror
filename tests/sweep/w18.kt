fun main() { val sb = StringBuilder("abc"); sb.insert(0, "x").reverse(); sb.setCharAt(0, 'Z'); println(sb); println(sb.length); sb.deleteCharAt(1); println(sb.toString()) }
